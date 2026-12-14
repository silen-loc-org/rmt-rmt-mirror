@JvmInline
value class EventId(val seq: Long)

class Ev(val id: EventId) {
    fun idOf(): EventId = id
}

fun pick(e: Ev?): EventId? = e?.id

fun show(e: Ev?) {
    val x: EventId? = e?.id
    println(x?.seq)
    val y: EventId? = e?.idOf()
    println(y?.seq)
    println(pick(e)?.seq)
    println(e?.id?.seq)
    println(e?.id)
    println(e?.idOf())
    println(pick(e))
}

fun main() {
    show(Ev(EventId(3L)))
    show(null)
}
