/* HellForge's real mod loader, with one more export that plays a short mission through its own event code. Without the
 * game, this calls what the loader's hooks on the game would call, and stands in for the game's side of them.
 * scripts/loader-test.sh builds it against the loader's source. */
#include "hellforge_modloader.c"

static void NoUpdate(void* manager, float dt) {}
static uint64_t NoKill(void* context, uint64_t creditor, uint32_t victim, uint32_t dealer, uint32_t kind, uint32_t element,
    uint64_t s7, uint64_t s8) { return 0; }

/* A game update that finds the game in this state. */
static void UpdateIn(uint8_t* game, uint32_t state)
{
    memcpy(game + EVT_STATE_AT, &state, sizeof state);
    TickDetour(NULL, 0.016f);
}

/* The local player's kills went up. */
static void KillsBy(int32_t added)
{
    HfStatEvent e = {{sizeof e, HF_ON_STAT, 0}};
    e.stat = HF_STAT_KILLS;
    e.added = e.total = e.unattributed = added;
    Raise(&e.info);
}

/* This machine closed a bug hole. */
static void CloseBughole(void)
{
    HfBugholeEvent e = {{sizeof e, HF_ON_BUGHOLE, 0}};
    e.entity = 79;
    e.stage = 3;
    e.owned = e.has_position = 1;
    e.position[0] = 10;
    e.position[1] = -20;
    e.position[2] = 1.5f;
    Raise(&e.info);
}

/* Another machine's message to each mod, as the backend brings it: the Kills(3) of examples/team-score, which starts with
 * the hash of its type's name. Another mod has no such type, and drops it. */
static void Message(void)
{
    static const char type[] = "team_score::Kills";
    uint64_t tag = Murmur64A(type, sizeof type - 1);
    char hex[2 * sizeof tag + 1], line[256], reply[256];
    ChannelHex((const uint8_t*)&tag, sizeof tag, hex);
    for (int i = 0; i < g_modCount; i++)
    {
        snprintf(line, sizeof line, "message\t1\t%s\t9\t%s03", g_mods[i].id, hex);
        ChannelRequest(line, reply, sizeof reply);
    }
}

/* The game as far as its entities. */
static uint8_t* StartGame(void)
{
    g_tickOriginal = NoUpdate;
    g_tickState = 1;
    g_kill = NoKill;
    /* There is no backend here. HellForge would say so in the mod's log as the mod writes to it on another thread, and the
     * two lines can then cut each other. This has it said already. */
    g_channelPipeDown = 1;

    /* Not Fire: once an event has fired, the watch thread looks for the game. */
    Deliver(HF_EVENT_GAME_LOADED);
    Deliver(HF_EVENT_ENTITIES_READY);

    /* The state is read through a pointer in game.dll's image. */
    uint8_t* image = calloc(1, EVT_PLAYERS + 8);
    uint8_t* game = calloc(1, EVT_STATE_AT + 4);
    memcpy(image + EVT_STATE_GAME, &game, sizeof game);
    g_eventsGame = (uintptr_t)image;
    return game;
}

__declspec(dllexport) void loader_test_events(void)
{
    uint8_t* game = StartGame();
    UpdateIn(game, HF_STATE_SHIP);
    UpdateIn(game, HF_STATE_MISSION);
    KillDetour(NULL, 0x1234, 77, 5, 0, 0, 0, 0);
    KillDetour(NULL, 0, 78, 0xFFFFFFFFu, 2, 0, 0, 0);
    KillsBy(2);
    CloseBughole();
    Message();
    UpdateIn(game, HF_STATE_SHIP);
    /* As at the end of a live change of the session's mods, though nothing changed. */
    Deliver(HF_EVENT_MODS_CHANGED);
    g_eventsGame = 0;
}

#include "content.c"
