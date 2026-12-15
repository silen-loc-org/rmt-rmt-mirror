@JvmInline
value class EventId(val seq: Long)

class Ev(val id: EventId)

fun d(e: Ev?) {
    println(e?.id)
}

fun main() {
    d(Ev(EventId(3L)))
    d(null)
}
