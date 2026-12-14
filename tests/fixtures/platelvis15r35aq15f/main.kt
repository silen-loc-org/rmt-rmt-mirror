// Elvis of a platform `Int!`/`Long!` Java call or local with a primitive right side (row 15r35aq15f), and
// a nullable value class read from a `Pair` with a reference elvis.

@JvmInline
value class Ticket(val id: Int)

fun direct(): Int = Integer.getInteger("p") ?: 0

fun local(): Int {
    val x = Integer.getInteger("p")
    return x ?: 0
}

fun longs(): Long = java.lang.Long.getLong("q") ?: 5L

fun tickets(p: Pair<Ticket?, Int?>): Any = p.first ?: "no ticket"

fun main() {
    println(direct())
    println(local())
    println(longs())
    println(tickets(Pair(null, 3)))
    println(tickets(Pair(Ticket(4), null)))
}
