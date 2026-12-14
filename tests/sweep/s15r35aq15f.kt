// Elvis of a platform `Int!`/`Long!` Java call or local with a primitive right side (row 15r35aq15f), run with
// a set property (non-null) and an unset one (null), and a nullable value class read from a `Pair` (`p.first ?: x`).

@JvmInline
value class Ticket(val id: Int)

fun e1(p: String): Int = Integer.getInteger(p) ?: 0

fun e2(p: String): Int {
    val x = Integer.getInteger(p)
    return x ?: 7
}

fun e3(p: String): Long = java.lang.Long.getLong(p) ?: 5L

fun e4(p: String): Long {
    val x = java.lang.Long.getLong(p)
    return x ?: -1L
}

fun e5(p: Pair<Ticket?, Int?>): Any = p.first ?: "none"

fun e6(p: Pair<Ticket?, Int?>): String = (p.first ?: "none").toString()

fun main() {
    println(e1("s15r35aq15f.a"))
    println(e2("s15r35aq15f.a"))
    println(e3("s15r35aq15f.b"))
    println(e4("s15r35aq15f.b"))
    println(e5(Pair(null, 1)))
    println(e5(Pair(Ticket(4), null)))
    println(e6(Pair(null, 1)))
    System.setProperty("s15r35aq15f.a", "41")
    System.setProperty("s15r35aq15f.b", "42")
    println(e1("s15r35aq15f.a"))
    println(e2("s15r35aq15f.a"))
    println(e3("s15r35aq15f.b"))
    println(e4("s15r35aq15f.b"))
}
