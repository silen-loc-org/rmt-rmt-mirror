@JvmInline
value class EventId(val seq: Long)

class Ev(val id: EventId)

fun chain(e: Ev?): Long? = e?.id?.seq

fun show(e: Ev?) {
    println(e?.id?.seq)
}

fun main() {
    show(Ev(EventId(3L)))
    show(null)
    println(chain(Ev(EventId(5L))))
    println(chain(null))
}
