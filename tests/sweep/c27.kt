// Config merge: maps of maps with getOrPut and mergeable defaults, Set algebra, and a string-keyed nested builder with buildMap.
class Settings private constructor(private val data: Map<String, Any>) {
    fun string(key: String): String? = data[key] as? String

    fun int(key: String): Int? = data[key] as? Int

    fun flag(key: String): Boolean = data[key] == true

    fun keys(): Set<String> = data.keys

    fun merge(other: Settings): Settings {
        val out = LinkedHashMap(data)
        for ((k, v) in other.data) out[k] = v
        return Settings(out)
    }

    fun render(): String = data.entries.joinToString(", ") { (k, v) -> "$k=$v" }

    companion object {
        fun build(block: MutableMap<String, Any>.() -> Unit): Settings =
            Settings(buildMap(block))

        val defaults: Settings = build {
            put("theme", "dark")
            put("retries", 3)
            put("verbose", false)
        }
    }
}

fun groupSkills(entries: List<Pair<String, String>>): Map<String, Set<String>> {
    val out = sortedMapOf<String, MutableSet<String>>()
    for ((person, skill) in entries) out.getOrPut(person) { sortedSetOf() }.add(skill)
    return out
}

fun main() {
    val user = Settings.build {
        put("theme", "light")
        put("name", "rin")
        put("retries", 5)
    }
    println(user.render())
    val merged = Settings.defaults.merge(user)
    println(merged.render())
    println(merged.string("theme"))
    println(merged.int("retries"))
    println(merged.int("theme"))
    println(merged.flag("verbose"))
    println(merged.keys())
    println(Settings.defaults.keys().size)

    val a = setOf(1, 2, 3, 4)
    val b = setOf(3, 4, 5)
    println(a union b)
    println(a intersect b)
    println(a subtract b)
    println(b.minus(a))
    println(a.containsAll(setOf(2, 3)))
    println(a.filter { it in b }.sum())

    val skills = groupSkills(
        listOf("ann" to "kotlin", "bob" to "rust", "ann" to "java", "ann" to "kotlin", "cy" to "go"),
    )
    println(skills)
    val shared = skills.getValue("ann") intersect skills.getValue("bob")
    println("shared=$shared")
    val everyone = skills.values.reduce { acc, s -> acc union s }
    println(everyone.sorted())
    println(skills.mapValues { it.value.size })
    println(skills.filterKeys { it != "cy" }.keys)
    val counts = mutableMapOf<String, Int>()
    for (word in "a b a c b a".split(' ')) counts.merge(word, 1, Int::plus)
    println(counts.toSortedMap())
    println(counts.getOrDefault("z", -1))
    println(counts.toList().sortedByDescending { it.second }.first())
}
