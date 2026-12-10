// An extension var with a setter body: the setter's implicit receiver is the extension receiver.
class Money(var raw: Int)

var Money.cents: Int
    get() = raw * 100
    set(v) {
        raw = v / 100
    }

fun main() {
    val m = Money(2)
    println(m.cents)
    m.cents = 700
    println(m.raw)
}
