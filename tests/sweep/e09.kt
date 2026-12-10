// A JSON-like printer: a sealed value hierarchy, recursive when expressions, string escaping with
// Char tests and a when over Char ranges, indentation with a StringBuilder and a default argument.
sealed class Json {
    object Null : Json()
    data class Bool(val value: Boolean) : Json()
    data class Num(val value: Double) : Json()
    data class Str(val value: String) : Json()
    class Arr(val items: List<Json>) : Json()
    class Obj(val fields: Map<String, Json>) : Json()
}

fun escape(s: String): String {
    val sb = StringBuilder("\"")
    for (ch in s) {
        when (ch) {
            '"' -> sb.append("\\\"")
            '\\' -> sb.append("\\\\")
            '\n' -> sb.append("\\n")
            '\t' -> sb.append("\\t")
            in '\u0000'..'\u001f' -> sb.append("\\u00").append(ch.code.toString(16).padStart(2, '0'))
            else -> sb.append(ch)
        }
    }
    return sb.append('"').toString()
}

fun render(j: Json, indent: Int = 0, step: Int = 2): String {
    val pad = " ".repeat(indent)
    val inner = " ".repeat(indent + step)
    return when (j) {
        is Json.Null -> "null"
        is Json.Bool -> if (j.value) "true" else "false"
        is Json.Num -> if (j.value == j.value.toLong().toDouble()) j.value.toLong().toString() else j.value.toString()
        is Json.Str -> escape(j.value)
        is Json.Arr -> if (j.items.isEmpty()) "[]" else
            j.items.joinToString(",\n", "[\n", "\n$pad]") { inner + render(it, indent + step, step) }
        is Json.Obj -> if (j.fields.isEmpty()) "{}" else
            j.fields.entries.joinToString(",\n", "{\n", "\n$pad}") { (k, v) ->
                inner + escape(k) + ": " + render(v, indent + step, step)
            }
    }
}

fun countNodes(j: Json): Int = when (j) {
    is Json.Arr -> 1 + j.items.sumOf { countNodes(it) }
    is Json.Obj -> 1 + j.fields.values.sumOf { countNodes(it) }
    else -> 1
}

fun maxDepth(j: Json): Int = when (j) {
    is Json.Arr -> 1 + (j.items.maxOfOrNull { maxDepth(it) } ?: 0)
    is Json.Obj -> 1 + (j.fields.values.maxOfOrNull { maxDepth(it) } ?: 0)
    else -> 0
}

fun main() {
    val doc = Json.Obj(
        linkedMapOf(
            "name" to Json.Str("rmt \"sweep\""),
            "version" to Json.Num(5.0),
            "ratio" to Json.Num(0.25),
            "tags" to Json.Arr(listOf(Json.Str("a\tb"), Json.Str("line\nbreak"), Json.Str("ctl\u0001"))),
            "empty" to Json.Arr(emptyList()),
            "meta" to Json.Obj(linkedMapOf("ok" to Json.Bool(true), "none" to Json.Null)),
            "nothing" to Json.Obj(emptyMap()),
            "matrix" to Json.Arr(listOf(Json.Arr(listOf(Json.Num(1.0), Json.Num(-2.5))), Json.Arr(listOf(Json.Bool(false))))),
        ),
    )
    println(render(doc))
    println("nodes=${countNodes(doc)} depth=${maxDepth(doc)}")
    println(render(Json.Num(42.0), 4, 4))
    println(escape("back\\slash and 'quote'"))
    println(render(Json.Arr(listOf(Json.Null, Json.Bool(false)))))
    println(Json.Str("x") == Json.Str("x"))
    println(Json.Num(1.5).copy(value = 2.0))
    println(Json.Null === Json.Null)
}
