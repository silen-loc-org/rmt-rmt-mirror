// An extension var with a setter body: the setter reads and writes the receiver's members (row 15u37k3).
class Money(var raw: Int)

var Money.cents: Int
    get() = raw * 100
    set(v) {
        raw = v / 100
    }

var Money?.label: String
    get() = if (this == null) "none" else "m${raw}"
    set(v) {
        if (this != null) raw = v.length
    }

fun main() {
    val m = Money(2)
    println(m.cents)
    m.cents = 700
    println(m.raw)
    println(m.cents + 1)
    m.cents = m.cents + 300
    println(m.cents)
}
