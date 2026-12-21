sealed class Json {
    object JNull : Json()
    data class JBool(val v: Boolean) : Json()
    data class JNum(val v: Double) : Json()
    data class JStr(val v: String) : Json()
    data class JArr(val items: List<Json>) : Json()
    data class JObj(val fields: Map<String, Json>) : Json()
}

fun escape(s: String): String {
    val sb = StringBuilder("\"")
    for (ch in s) {
        when (ch) {
            '"' -> sb.append("\\\"")
            '\\' -> sb.append("\\\\")
            '\n' -> sb.append("\\n")
            '\t' -> sb.append("\\t")
            else -> if (ch < ' ') sb.append("\\u%04x".format(ch.code)) else sb.append(ch)
        }
    }
    return sb.append('"').toString()
}

fun render(j: Json, indent: Int, sb: StringBuilder) {
    val pad = "  ".repeat(indent)
    when (j) {
        Json.JNull -> sb.append("null")
        is Json.JBool -> sb.append(if (j.v) "true" else "false")
        is Json.JNum -> {
            val d = j.v
            if (d == Math.rint(d) && Math.abs(d) < 1e15) sb.append(d.toLong()) else sb.append(d)
        }
        is Json.JStr -> sb.append(escape(j.v))
        is Json.JArr -> {
            if (j.items.isEmpty()) {
                sb.append("[]")
                return
            }
            sb.append("[\n")
            j.items.forEachIndexed { i, item ->
                sb.append(pad).append("  ")
                render(item, indent + 1, sb)
                if (i < j.items.size - 1) sb.append(',')
                sb.append('\n')
            }
            sb.append(pad).append(']')
        }
        is Json.JObj -> {
            if (j.fields.isEmpty()) {
                sb.append("{}")
                return
            }
            sb.append("{\n")
            val entries = j.fields.entries.toList()
            for ((i, e) in entries.withIndex()) {
                sb.append(pad).append("  ").append(escape(e.key)).append(": ")
                render(e.value, indent + 1, sb)
                sb.append(if (i < entries.size - 1) ",\n" else "\n")
            }
            sb.append(pad).append('}')
        }
    }
}

fun pretty(j: Json): String = StringBuilder().also { render(j, 0, it) }.toString()

fun countNodes(j: Json): Int = when (j) {
    is Json.JArr -> 1 + j.items.sumOf { countNodes(it) }
    is Json.JObj -> 1 + j.fields.values.sumOf { countNodes(it) }
    else -> 1
}

fun maxDepth(j: Json): Int = when (j) {
    is Json.JArr -> 1 + (j.items.maxOfOrNull { maxDepth(it) } ?: 0)
    is Json.JObj -> 1 + (j.fields.values.maxOfOrNull { maxDepth(it) } ?: 0)
    else -> 0
}

fun main() {
    val doc = Json.JObj(
        linkedMapOf(
            "name" to Json.JStr("rmt \"sweep\"\n"),
            "version" to Json.JNum(2.5),
            "count" to Json.JNum(42.0),
            "tags" to Json.JArr(listOf(Json.JStr("a"), Json.JStr("tab\there"), Json.JNull)),
            "empty" to Json.JArr(emptyList()),
            "nested" to Json.JObj(
                mapOf(
                    "ok" to Json.JBool(true),
                    "list" to Json.JArr(listOf(Json.JNum(-1.0), Json.JObj(emptyMap()))),
                    "ctrl" to Json.JStr("bell\u0007"),
                ),
            ),
        ),
    )
    println(pretty(doc))
    println("nodes=${countNodes(doc)} depth=${maxDepth(doc)}")
    println(pretty(Json.JArr(listOf(Json.JNum(1e20), Json.JNum(0.125)))))
    val flat = Json.JArr((1..4).map { Json.JNum(it * 1.5) })
    println(pretty(flat).lines().size)
    println(pretty(flat))
    println(escape("plain"))
    println(pretty(Json.JObj(emptyMap())) + " " + pretty(Json.JNull))
    val sizes = listOf(doc, flat, Json.JBool(false)).map { pretty(it).length }
    println(sizes)
}
