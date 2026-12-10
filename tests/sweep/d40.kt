// An event pipeline: value-class payloads, kotlin.Result handlers, generic interfaces and data class equality.
@JvmInline
value class EventId(val seq: Long)

@JvmInline
value class Payload(val body: String)

data class Event<T>(val id: EventId, val kind: String, val data: T)

fun interface Handler<T> {
    fun handle(e: Event<T>): Result<String>
}

interface Sink2<T> {
    fun emit(line: String)
    fun collected(): List<T>
}

class ListSink<T> : Sink2<T> {
    private val lines = ArrayList<String>()
    private val values = ArrayList<T>()
    override fun emit(line: String) {
        lines.add(line)
    }
    fun record(v: T) {
        values.add(v)
    }
    override fun collected(): List<T> = values.toList()
    fun dump(): String = lines.joinToString("; ")
}

fun <T> dispatch(events: List<Event<T>>, handler: Handler<T>, sink: ListSink<T>) {
    for (e in events) {
        val r = handler.handle(e)
        r.onSuccess { sink.emit("ok ${e.id.seq}: $it") }
        r.onFailure { sink.emit("fail ${e.id.seq}: ${it.message}") }
        sink.record(e.data)
    }
}

fun main() {
    val events = listOf(
        Event(EventId(1L), "text", Payload("hello")),
        Event(EventId(2L), "text", Payload("")),
        Event(EventId(3L), "text", Payload("bye")),
    )
    println(events.first())
    println(events.map { it.data })

    val nonEmpty = Handler<Payload> { e ->
        if (e.data.body.isEmpty()) Result.failure(IllegalArgumentException("empty payload"))
        else Result.success(e.data.body.uppercase())
    }
    val sink = ListSink<Payload>()
    dispatch(events, nonEmpty, sink)
    println(sink.dump())
    println(sink.collected())
    println(sink.collected().map { it.body.length })

    val counter = object : Handler<Payload> {
        var seen = 0
        override fun handle(e: Event<Payload>): Result<String> {
            seen++
            return Result.success("#$seen:${e.kind}")
        }
    }
    val sink2 = ListSink<Payload>()
    dispatch(events, counter, sink2)
    println(sink2.dump())
    println(counter.seen)

    val ints = listOf(Event(EventId(9L), "num", 41), Event(EventId(10L), "num", -1))
    val numHandler = Handler<Int> { e ->
        runCatching { check(e.data > 0) { "negative ${e.data}" }; (e.data + 1).toString() }
    }
    val sink3 = ListSink<Int>()
    dispatch(ints, numHandler, sink3)
    println(sink3.dump())
    println(sink3.collected())

    val first = events[0]
    println(first == Event(EventId(1L), "text", Payload("hello")))
    println(first.copy(data = Payload("changed")))
    println(setOf(first, first.copy()).size)
    println(events.groupBy { it.data.body.isEmpty() }.mapValues { it.value.map { e -> e.id.seq } })
    println(events.sortedByDescending { it.id.seq }.map { it.kind })
    val lastId: EventId? = events.lastOrNull()?.id
    println(lastId)
    println(lastId?.seq?.plus(100L))
    println(Sink2Check.describe(sink))
}

object Sink2Check {
    fun describe(s: Sink2<Payload>): String = "collected=${s.collected().size}"
}
