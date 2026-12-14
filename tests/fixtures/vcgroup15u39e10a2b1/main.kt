// A data class with value class fields: its toString, hashCode and equals call the `-impl` statics of the value
// class, and componentN, copy and copy$default are mangled (`component1-<hash>`, `copy-<hash>`), with copy calling
// the constructor that takes the DefaultConstructorMarker (row 15u39e10a2b1).
@JvmInline
value class EventId(val seq: Long)

@JvmInline
value class Meters(val v: Int)

data class Holder(val id: EventId, val n: Int)

data class Wrapped(val m: Meters, val label: String)

fun main() {
    val h = Holder(EventId(1L), 2)
    println(h)
    println(h.hashCode() == Holder(EventId(1L), 2).hashCode())
    println(h == Holder(EventId(1L), 2))
    println(h.copy(n = 5))
    println(h.copy(id = EventId(9L)))
    println(h.component1())
    val w = Wrapped(Meters(3), "x")
    println(w)
    println(w.copy(label = "y"))
}
