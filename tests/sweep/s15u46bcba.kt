// Row 15u46bcba: a class's delegates named after their property, with markers of `mapValues` and `let`.
class Settings(private val values: Map<String, Any>) {
    val theme: String by values.mapValues { it.value.toString() }.withDefault { "none" }
    val volume: Int by lazy { values["volume"] as Int }
    val lang: String by values.withDefault { "en" }.let { m -> lazy { m.getValue("lang").toString() } }
}

fun main() {
    val s = Settings(mapOf("theme" to "dark", "volume" to 7, "lang" to "fr"))
    println(s.theme)
    println(s.volume + 1)
    println(s.lang)
    val t = Settings(mapOf("volume" to 3))
    println(t.theme)
    println(t.lang)
}
