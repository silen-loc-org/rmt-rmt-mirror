class TraceId(val value: String) {
    companion object {
        fun new(): TraceId = TraceId("n")
    }
}

data class Traces(val traceId: TraceId, val spanId: TraceId, val parentSpanId: TraceId?, val sampled: Boolean = true)

class Event(val latency: Long, val count: Int) {
    override fun hashCode(): Int {
        var result = latency.hashCode()
        result = 31 * result + count.hashCode()
        return result
    }
}

fun child(previous: Traces): Traces = previous.run {
    val updated = copy(parentSpanId = spanId, spanId = TraceId.new())
    updated
}

fun plain(previous: Traces): Traces {
    val updated = previous.copy(parentSpanId = previous.spanId, spanId = TraceId.new())
    return updated
}

fun main() {
    val t = Traces(TraceId("a"), TraceId("b"), null)
    println(child(t).spanId.value + plain(t).parentSpanId?.value)
    println(Event(1L, 2).hashCode())
}
