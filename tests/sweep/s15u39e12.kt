// Top-level extensions on a value class of the module: an operator compareTo used by `>`, `<=` and sorting,
// plain extensions taking and returning the value class, and an extension over a value class with a String.
@JvmInline
value class Cents(val raw: Long)

@JvmInline
value class Tag(val text: String)

operator fun Cents.compareTo(o: Cents): Int = raw.compareTo(o.raw)

fun Cents.bump(k: Int): Cents = Cents(raw + k)

fun Cents.show(): String = "c" + raw

fun Tag.width(): Int = text.length

fun Tag.loud(): Tag = Tag(text.uppercase())

class Account(val opening: Cents) {
    fun withdraw(amount: Cents): Boolean {
        if (amount > opening) return false
        return amount <= Cents(1000)
    }
}

fun main() {
    println(Cents(99) > Cents(100))
    println(Cents(5) <= Cents(5))
    println(Cents(5).compareTo(Cents(3)))
    val sorted = listOf(Cents(40), Cents(-3), Cents(12)).sortedBy { it.raw }
    println(sorted.map { it.show() })
    println(Account(Cents(10)).withdraw(Cents(20)))
    println(Account(Cents(10)).withdraw(Cents(5)))
    val c = Cents(7).bump(2).bump(-1)
    println(c.show())
    println(Cents(1).show())
    println(Tag("abc").width())
    println(Tag("mix").loud().width())
    println(Tag("q").loud().text)
    println(if (Cents(3) > Cents(2)) "bigger" else "smaller")
}
