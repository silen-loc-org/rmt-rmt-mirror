// Row 15u46bcba: the markers of a class's delegate expression are named after the property (`$i$a$-let-Settings$lang$3`),
// not `lang_delegate`; the lambdas keep `_delegate`. kotlinc keeps the `let` parameter in slot 3 (rmt: 2), still pending.
class Settings(private val values: Map<String, Any>) {
    val theme: String by values.mapValues { it.value.toString() }.withDefault { "none" }
    val lang: String by values.withDefault { "en" }.let { m -> lazy { m.getValue("lang").toString() } }
}

fun main() {
    val s = Settings(mapOf("theme" to "dark", "lang" to "fr"))
    println(s.theme)
    println(s.lang)
}
