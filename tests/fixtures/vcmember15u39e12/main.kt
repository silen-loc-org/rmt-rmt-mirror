@JvmInline
value class Cents(val raw: Long)

operator fun Cents.compareTo(o: Cents): Int = raw.compareTo(o.raw)

fun Cents.bump(k: Int): Cents = Cents(raw + k)

fun Cents.show(): String = "c" + raw

class Account(val opening: Cents) {
    fun withdraw(amount: Cents): Boolean {
        if (amount > opening) return false
        return true
    }
}

fun main() {
    println(Cents(99) > Cents(100))
    println(Cents(5).compareTo(Cents(3)))
    println(Account(Cents(10)).withdraw(Cents(20)))
    val c = Cents(7).bump(2)
    println(c.show())
    println(Cents(1).show())
}
