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

__declspec(dllexport) void loader_test_events(void)
{
    g_tickOriginal = NoUpdate;
    g_tickState = 1;
    g_kill = NoKill;

    /* Not Fire: once an event has fired, the watch thread looks for the game. */
    Deliver(HF_EVENT_GAME_LOADED);
    Deliver(HF_EVENT_ENTITIES_READY);

    /* The state is read through a pointer in game.dll's image. */
    uint8_t* image = calloc(1, EVT_PLAYERS + 8);
    uint8_t* game = calloc(1, EVT_STATE_AT + 4);
    memcpy(image + EVT_STATE_GAME, &game, sizeof game);
    g_eventsGame = (uintptr_t)image;

    UpdateIn(game, HF_STATE_SHIP);
    UpdateIn(game, HF_STATE_MISSION);
    KillDetour(NULL, 0x1234, 77, 5, 0, 0, 0, 0);
    KillDetour(NULL, 0, 78, 0xFFFFFFFFu, 2, 0, 0, 0);
    UpdateIn(game, HF_STATE_SHIP);
    g_eventsGame = 0;
}
