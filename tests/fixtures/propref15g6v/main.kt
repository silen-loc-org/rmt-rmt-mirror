class TraceId(val value: String)

class Holder {
    companion object {
        val X_NAME: Any = TraceId::value
        val X_MAKE: Any = ::TraceId
    }
}

fun pick(): Any = TraceId::value

fun pick2(): (TraceId) -> String {
    val f: (TraceId) -> String = TraceId::value
    return f
}

fun make(): Any = ::TraceId

fun main() {
    println(Holder.X_NAME)
    println(Holder.X_MAKE)
    println(pick())
    println(pick2())
    println(make())
}
