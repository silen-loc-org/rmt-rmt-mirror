// Value classes inside Pair and Triple chains, with destructuring and generic swaps.
@JvmInline
value class Ticket(val id: Int)

@JvmInline
value class Seat(val code: String)

fun <A, B> swapPair(p: Pair<A, B>): Pair<B, A> = Pair(p.second, p.first)

fun <A, B, C> rotate(t: Triple<A, B, C>): Triple<B, C, A> = Triple(t.second, t.third, t.first)

fun <A, B> zipPairs(a: List<A>, b: List<B>): List<Pair<A, B>> = a.zip(b)

fun <T> lastPair(list: List<Pair<T, T>>): Pair<T, T>? = list.lastOrNull()

fun assign(tickets: List<Ticket>, seats: List<Seat>): List<Triple<Ticket, Seat, Boolean>> =
    tickets.zip(seats) { t, s -> Triple(t, s, t.id % 2 == 0) }

fun main() {
    val t = Ticket(7)
    val s = Seat("B12")
    val p = t to s
    println(p)
    println(swapPair(p))
    println(swapPair(swapPair(p)))
    val (ticket, seat) = p
    println("$ticket $seat")
    println(ticket.id + seat.code.length)

    val triple = Triple(Ticket(1), Seat("A1"), 3.5)
    println(triple)
    println(rotate(triple))
    println(rotate(rotate(triple)).first)
    val (x, y, z) = rotate(triple)
    println(z.id)
    println(x)

    val rows = assign(listOf(Ticket(2), Ticket(5), Ticket(8)), listOf(Seat("C1"), Seat("C2"), Seat("C3")))
    println(rows)
    for ((tk, st, even) in rows) println("${tk.id}:${st.code}:$even")
    println(rows.filter { it.third }.map { it.first })
    println(rows.map { it.second.code }.joinToString("/"))

    val zipped = zipPairs(listOf(Ticket(10), Ticket(11)), listOf('p', 'q'))
    println(zipped)
    println(zipped.map { it.second })
    println(lastPair(listOf(Ticket(1) to Ticket(2), Ticket(3) to Ticket(4))))
    println(lastPair(emptyList<Pair<Seat, Seat>>()))
    val pairOfPairs = Pair(Ticket(0) to Seat("Z"), listOf(Ticket(9)))
    println(pairOfPairs)
    println(pairOfPairs.first.second)
    println(pairOfPairs.second.single().id)

    val nullable: Pair<Ticket?, Seat?> = Pair(null, Seat("N"))
    println(nullable)
    println(nullable.first ?: "no ticket")
    println(nullable.second?.code)
    val triples = listOf(Triple(1L, 'a', Ticket(3)), Triple(2L, 'b', Ticket(4)))
    println(triples)
    println(triples.sumOf { it.first })
    println(triples.map { it.third.id })
    println(triples.associate { it.second to it.third })
    println(triples.map { it.first })
    val eq = Ticket(7) to Seat("B12")
    println(eq == p)
    println(eq.hashCode() == p.hashCode())
    println(mapOf(p to "booked"))
    println(mapOf(p to "booked")[eq])
    println(Pair(Seat("x"), Seat("x")).let { (l, r) -> l == r })
    println(Triple(Ticket(1), Ticket(1), Ticket(2)).toList())
}
