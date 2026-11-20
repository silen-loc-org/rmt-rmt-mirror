class TraceId(val value: String)

fun wrap(make: (String) -> TraceId, text: String): TraceId = make(text)

fun main() {
    val id = wrap(::TraceId, "abc")
    println(id.value)
    val f: (String) -> TraceId = ::TraceId
    println(f("x").value)
}
