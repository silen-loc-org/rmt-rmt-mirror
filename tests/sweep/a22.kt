// Smart casts, safe casts, Any-typed values, and nullable generics.
sealed class Json {
    data class JStr(val s: String) : Json()
    data class JNum(val n: Double) : Json()
    data class JArr(val items: List<Json>) : Json()
    data class JObj(val fields: Map<String, Json>) : Json()
    object JNull : Json()
}

fun render(j: Json): String = when (j) {
    is Json.JStr -> "\"${j.s}\""
    is Json.JNum -> if (j.n % 1.0 == 0.0) j.n.toLong().toString() else j.n.toString()
    is Json.JArr -> j.items.joinToString(",", "[", "]") { render(it) }
    is Json.JObj -> j.fields.entries.joinToString(",", "{", "}") { (k, v) -> "\"$k\":${render(v)}" }
    Json.JNull -> "null"
}

fun describeAny(x: Any?): String = when (x) {
    null -> "null!"
    is String -> "string of ${x.length}"
    is Int -> if (x > 0) "positive int" else "int"
    is List<*> -> "list with ${x.size} items, first=${x.firstOrNull()}"
    is Json -> "json:${render(x)}"
    else -> "other ${x?.javaClass?.simpleName}"
}

fun asNumber(j: Json?): Double? {
    val n = j as? Json.JNum ?: return null
    return n.n
}

fun pickFirst(vararg xs: String?): String? {
    for (x in xs) {
        if (x != null && x.isNotBlank()) return x.trim()
    }
    return null
}

fun main() {
    val doc = Json.JObj(
        mapOf(
            "name" to Json.JStr("rmt"),
            "tags" to Json.JArr(listOf(Json.JStr("a"), Json.JNum(2.0), Json.JNull)),
            "ratio" to Json.JNum(0.25),
        )
    )
    println(render(doc))
    println(asNumber(Json.JNum(3.5)))
    println(asNumber(Json.JStr("x")))
    println(asNumber(null))
    val values: List<Any?> = listOf("hey", 4, -2, null, listOf(1, 2), Json.JNull, 1.5)
    for (v in values) println(describeAny(v))
    println(pickFirst(null, "  ", " z "))
    println(pickFirst(null))
    val obj = doc.fields["tags"]
    if (obj is Json.JArr && obj.items.size > 2) {
        println("tags ok: ${obj.items.size}")
    }
    var anyVal: Any = "text"
    if (anyVal is String) println(anyVal.length)
    anyVal = 12
    println(anyVal is Int && anyVal > 10)
    val maybe: String? = values.firstOrNull { it is String } as String?
    println(maybe?.uppercase())
}
