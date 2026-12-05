class TraceId(val value: String)

fun pick(): (TraceId) -> String = TraceId::value

fun main() {
    println(pick()(TraceId("a")))
}
