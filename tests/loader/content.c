/* What the loader has of a mod once it is set up, as text that does not depend on how the mod said it: not the calls, their
 * order, the ids or the names, but for the last part of an icon's. Two mods with the same text add the same to the game.
 * scripts/ab-test.sh compares a port with its original by it. Included by events.c.
 *
 * It starts at the stratagems, by title. What they use of the mod's gets a number (#1, #2...) where it first comes up, and
 * is written out after. What nothing uses is at the end. */

enum { OWN_ENTITY, OWN_PROJECTILE, OWN_DAMAGE, OWN_ABILITY };
static const char* const kOwn[] = {"entity", "projectile", "damage", "ability"};
static struct { int kind; uint64_t id; } g_own[1024];
static int g_ownSeen;
static FILE* g_out;

static int IsOwn(int kind, uint64_t id)
{
    switch (kind)
    {
    case OWN_ENTITY: return ModEntity(id) != NULL;
    case OWN_PROJECTILE: return id >= PRJ_VANILLA && id < PRJ_VANILLA + g_projectileCount;
    case OWN_DAMAGE: return id >= DMG_VANILLA && id < DMG_VANILLA + g_damageCount;
    default: return id >= ABL_FIRST && id < ABL_FIRST + g_abilityCount;
    }
}

/* The number of something of the mod's, or the game's own id. */
static void WriteUse(int kind, uint64_t id)
{
    if (!IsOwn(kind, id)) { fprintf(g_out, "%llx", (unsigned long long)id); return; }
    int at = 0;
    while (at < g_ownSeen && (g_own[at].kind != kind || g_own[at].id != id)) at++;
    if (at == (int)(sizeof g_own / sizeof g_own[0])) { fprintf(g_out, "too many"); return; }
    if (at == g_ownSeen) { g_own[at].kind = kind; g_own[at].id = id; g_ownSeen++; }
    fprintf(g_out, "#%d", at + 1);
}

static void WriteText(const char* what, uint32_t id)
{
    if (id == 0) return; /* the base's */
    const char* text = "?";
    for (int i = 0; i < g_textCount; i++) if (g_texts[i].id == id) text = g_texts[i].text;
    fprintf(g_out, "  %s: %s\n", what, text);
}

/* How many of the edit's bytes it still has after the later ones. */
static int BytesLeft(int edit)
{
    const FieldEdit* e = &g_edits[edit];
    int left = 0;
    for (uint32_t byte = e->field->offset; byte < e->field->offset + e->field->size; byte++)
    {
        int over = 0;
        for (int i = edit + 1; i < g_editCount; i++)
        {
            const FieldEdit* o = &g_edits[i];
            over |= o->entity == e->entity && o->component == e->component && o->kind != EDIT_TAG && byte >= o->field->offset &&
                byte < o->field->offset + o->field->size;
        }
        left += !over;
    }
    return left;
}

static int ByField(const void* a, const void* b)
{
    const FieldEdit* x = &g_edits[*(const int*)a], * y = &g_edits[*(const int*)b];
    int order = strcmp(x->component->name, y->component->name);
    if (order == 0) order = (int)x->field->offset - (int)y->field->offset;
    if (order == 0) order = memcmp(x->value, y->value, sizeof x->value); /* tags */
    return order != 0 ? order : *(const int*)a - *(const int*)b;
}

/* Whether both give elements of the same array the same value. */
static int SameArray(const FieldEdit* a, const FieldEdit* b)
{
    size_t name = strcspn(a->field->name, "[");
    return a->field->name[name] == '[' && a->component == b->component && !strncmp(a->field->name, b->field->name, name + 1) &&
        a->kind == b->kind && a->from == b->from && !memcmp(a->value, b->value, sizeof a->value);
}

/* The changes to an entity's records, or with a table to the row of that id. */
static void WriteEdits(uint64_t id, const char* table)
{
    int count = 0, * edits = calloc((size_t)g_editCount + 1, sizeof *edits);
    if (edits == NULL) { fprintf(g_out, "  out of memory\n"); return; }
    for (int i = 0; i < g_editCount; i++)
        if (g_edits[i].entity == id && (table != NULL ? !strcmp(g_edits[i].component->component, table) : !g_edits[i].table)) edits[count++] = i;
    qsort(edits, (size_t)count, sizeof *edits, ByField);
    for (int i = 0; i < count; i++)
    {
        const FieldEdit* e = &g_edits[edits[i]];
        uint64_t value = 0;
        memcpy(&value, e->value, sizeof value);
        if (e->kind == EDIT_TAG) { fprintf(g_out, "  tag %016llx %s\n", (unsigned long long)value, e->present ? "added" : "removed"); continue; }
        int left = BytesLeft(edits[i]);
        if (left == 0) continue;
        fprintf(g_out, "  %s.%s", e->component->name, e->field->name);
        int last = i;
        while (last + 1 < count && SameArray(e, &g_edits[edits[last + 1]]) && BytesLeft(edits[last + 1]) == e->field->size) last++;
        if (last > i) fprintf(g_out, " to %s", strchr(g_edits[edits[last]].field->name, '['));
        i = last;
        if (left < e->field->size) fprintf(g_out, " (%d bytes)", left);
        if (e->kind == EDIT_COPY) { fprintf(g_out, " as "); WriteUse(OWN_ENTITY, e->from); }
        else
        {
            fprintf(g_out, " = ");
            float number;
            memcpy(&number, &value, sizeof number);
            if (e->field->type == HF_TYPE_F32) fprintf(g_out, "%g", (double)number);
            else if (e->field->ref == REF_DAMAGE) WriteUse(OWN_DAMAGE, value);
            else if (e->field->type == HF_TYPE_U64) WriteUse(OWN_ENTITY, value);
            else if (!strcmp(e->component->name, "AbilityWeapon")) WriteUse(OWN_ABILITY, value);
            /* the bombardment's shells and the rounds of a magazine are projectiles too */
            else if (e->field->ref == REF_PROJECTILE || !strcmp(e->component->name, "Bombardment") || !strcmp(e->component->name, "WeaponMagazine"))
                WriteUse(OWN_PROJECTILE, value);
            else fprintf(g_out, "%llx", (unsigned long long)value);
        }
        fprintf(g_out, "\n");
    }
    free(edits);
}

static void WriteEntity(const Weapon* w)
{
    fprintf(g_out, "  base %llx model %llx unit %llx\n", (unsigned long long)w->baseEntity, (unsigned long long)w->modelFrom, (unsigned long long)w->unit);
    WriteText("title", w->text[0]);
    WriteText("in capitals", w->text[1]);
    WriteText("description", w->text[2]);
    WriteText("designation", w->text[3]);
    fprintf(g_out, "  records of its own:");
    if (w->ownAll) fprintf(g_out, " all");
    else
        for (int c = 0; c < MAX_COMPONENTS; c++)
            for (int i = 0; i < w->ownCount; i++) if (w->own[i] == (uint32_t)c) fprintf(g_out, " %d", c);
    fprintf(g_out, "\n");
    for (int i = 0; i < w->partCount; i++) fprintf(g_out, "  part %u of %llx\n", w->parts[i].component, (unsigned long long)w->parts[i].from);
    if (w->behaviour >= BHV_FIRST && w->behaviour < BHV_FIRST + g_behaviourCount)
    {
        const Behaviour* b = &g_behaviours[w->behaviour - BHV_FIRST];
        fprintf(g_out, "  behaviour of %u: holds %llu us, bursts %llu us, orbit %g at %g, faces %d, reserve %d, aims %g\n", b->base->id,
            (unsigned long long)b->holdMicroseconds, (unsigned long long)b->burstMicroseconds, (double)b->radius, (double)b->height, b->face,
            b->reserveRounds, (double)b->aimHeight);
    }
    else if (w->behaviour != 0) fprintf(g_out, "  behaviour %u\n", w->behaviour);
    WriteEdits(w->entity, NULL);
}

/* HellForge writes the explosions of an HfProjectile to the same fields that a mod can set. */
static void WriteProjectile(const Projectile* p)
{
    fprintf(g_out, "  base %u look %u effects %llx %llx damage ", p->base, p->visualFrom, (unsigned long long)p->spawnEffect, (unsigned long long)p->flightEffect);
    WriteUse(OWN_DAMAGE, p->damage);
    fprintf(g_out, "\n");
    if (p->impact != 0) fprintf(g_out, "  ProjectileSettings.impact_explosion = %x\n", p->impact);
    if (p->expiry != 0) fprintf(g_out, "  ProjectileSettings.expiry_explosion = %x\n", p->expiry);
    WriteEdits(p->type, "ProjectileSettings");
}

static void WriteOwn(int kind, uint64_t id)
{
    if (kind == OWN_ENTITY) WriteEntity(ModEntity(id));
    else if (kind == OWN_PROJECTILE) WriteProjectile(&g_projectiles[id - PRJ_VANILLA]);
    else if (kind == OWN_DAMAGE)
    {
        fprintf(g_out, "  base %u x%g\n", g_damages[id - DMG_VANILLA].base, (double)g_damages[id - DMG_VANILLA].scale);
        WriteEdits(id, "DamageInfo");
    }
    else
    {
        const Ability* a = &g_abilities[id - ABL_FIRST];
        fprintf(g_out, "  base %u holds %u ticks, sounds %08x %08x %08x, package %016llx, holds a launch %d\n", a->base, a->holdTicks,
            a->startEvent, a->secondEvent, a->finalEvent, (unsigned long long)a->package, a->holdsLaunch);
    }
}

static void WriteStratagem(const Stratagem* s)
{
    fprintf(g_out, "stratagem %s\n", s->title);
    WriteText("name", s->text[1]);
    WriteText("in capitals", s->text[0]);
    WriteText("description", s->text[2]);
    const char* icon = strrchr(s->iconName, '/');
    fprintf(g_out, "  base %u cooldown %g uses %d icon %s\n  code", s->base, (double)s->cooldown, s->uses, icon != NULL ? icon + 1 : s->iconName);
    for (uint32_t i = 0; i < s->codeLength; i++) fprintf(g_out, " %x", s->code[i]);
    fprintf(g_out, "\n  payload");
    for (uint32_t i = 0; i < s->payloadCount; i++) { fprintf(g_out, " "); WriteUse(OWN_ENTITY, s->payload[i]); }
    fprintf(g_out, "\n  package %llx item %x category %u beam %u flags %x\n", (unsigned long long)s->package, s->loadsItem, s->category, s->beam, s->flags);
    if (s->selectionCategory != 0)
    {
        const StratagemCategory* c = &g_stratagemCategories[s->selectionCategory - 1];
        fprintf(g_out, "  under %s (at %d) at %d\n", c->title, c->order, s->selectionOrder);
    }
    fprintf(g_out, "  editor page %u:", s->editorLike);
    for (const HfEditorEntity* e = s->editorEntities; e->entity != 0; e++) { fprintf(g_out, " "); WriteUse(OWN_ENTITY, e->entity); fprintf(g_out, " like %llx", (unsigned long long)e->like); }
    fprintf(g_out, "\n");
}

static int ByTitle(const void* a, const void* b) { return strcmp((*(const Stratagem* const*)a)->title, (*(const Stratagem* const*)b)->title); }

static uint64_t g_packagesAsked[64];
static int g_packagesAskedCount;

/* In place of load_package, which refuses all without the game. */
static int AskPackage(HfMod* mod, uint64_t package)
{
    int at = 0;
    while (at < g_packagesAskedCount && g_packagesAsked[at] < package) at++;
    if (at < g_packagesAskedCount && g_packagesAsked[at] == package) return HF_PACKAGE_LOADING;
    if (g_packagesAskedCount == 64) return 0;
    memmove(&g_packagesAsked[at + 1], &g_packagesAsked[at], (size_t)(g_packagesAskedCount++ - at) * sizeof g_packagesAsked[0]);
    g_packagesAsked[at] = package;
    return HF_PACKAGE_LOADING;
}

static void WriteUnused(int kind, uint64_t id)
{
    for (int i = 0; i < g_ownSeen; i++) if (g_own[i].kind == kind && g_own[i].id == id) return;
    fprintf(g_out, "nothing uses this %s\n", kOwn[kind]);
    WriteOwn(kind, id);
}

/* Starts the game, and has two missions in which each of the mod's stratagems is called in and each of its entities spawns. */
static void CallAllIn(const Stratagem* const* stratagems)
{
    uint8_t* game = StartGame();
    UpdateIn(game, HF_STATE_SHIP);
    for (int i = 0; i < g_modCount; i++) ApiLog(&g_mods[i], "the missions start");
    for (int mission = 0; mission < 2; mission++)
    {
        UpdateIn(game, HF_STATE_MISSION);
        for (uint32_t i = 0; i < g_stratagemCount; i++)
        {
            HfStratagemEvent e = {{sizeof e, HF_ON_STRATAGEM, 0}};
            e.type = stratagems[i]->type;
            e.position[0] = (float)i + 0.25f;
            e.position[1] = -3;
            Raise(&e.info);
        }
        for (int i = 0; i <= mission; i++)
            for (int own = 0; own < g_ownSeen; own++)
            {
                if (g_own[own].kind != OWN_ENTITY) continue;
                HfSpawnEvent e = {{sizeof e, HF_ON_SPAWN, 0}};
                e.entity = (uint32_t)(100 * i + own);
                e.resource = g_own[own].id;
                Raise(&e.info);
            }
        UpdateIn(game, HF_STATE_SHIP);
    }
    g_eventsGame = 0;
}

/* 0 when the file is written. */
__declspec(dllexport) int loader_test_content(const wchar_t* path)
{
    g_out = _wfopen(path, L"wb");
    if (g_out == NULL) return 1;
    const Stratagem** stratagems = calloc(g_stratagemCount + 1, sizeof *stratagems);
    if (stratagems == NULL) { fclose(g_out); return 1; }
    for (uint32_t i = 0; i < g_stratagemCount; i++) stratagems[i] = &g_stratagems[i];
    qsort(stratagems, g_stratagemCount, sizeof *stratagems, ByTitle);

    for (uint32_t i = 0; i < g_stratagemCount; i++) WriteStratagem(stratagems[i]);
    for (int i = 0; i < g_ownSeen; i++) { fprintf(g_out, "#%d, %s\n", i + 1, kOwn[g_own[i].kind]); WriteOwn(g_own[i].kind, g_own[i].id); }
    for (int i = 0; i < g_weaponCount; i++) WriteUnused(OWN_ENTITY, g_weapons[i].entity);
    for (uint32_t i = 0; i < g_projectileCount; i++) WriteUnused(OWN_PROJECTILE, PRJ_VANILLA + i);
    for (uint32_t i = 0; i < g_damageCount; i++) WriteUnused(OWN_DAMAGE, DMG_VANILLA + i);
    for (uint32_t i = 0; i < g_abilityCount; i++) WriteUnused(OWN_ABILITY, ABL_FIRST + i);
    /* a mod that adds these needs more here */
    fprintf(g_out, "others: %u explosions, %u beams, %u arcs\n", g_explosionCount, g_beams.count, g_arcs.count);

    g_api.load_package = AskPackage;
    CallAllIn(stratagems);
    fprintf(g_out, "packages:");
    for (int i = 0; i < g_packagesAskedCount; i++) fprintf(g_out, " %016llx", (unsigned long long)g_packagesAsked[i]);
    fprintf(g_out, "\nlistens to:");
    for (uint32_t kind = 0; kind < EVT_KINDS; kind++) if (AnyListener(kind)) fprintf(g_out, " %s", EventName(kind));
    fprintf(g_out, "\n");
    free(stratagems);
    return fclose(g_out) != 0;
}
