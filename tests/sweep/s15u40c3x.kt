@JvmInline
value class Slot(val n: Long)

@JvmInline
value class Token(val text: String)

@JvmInline
value class Count(val c: Int)

fun bump(s: Slot): Long = s.n + 1

fun shout(t: Token): String = t.text.uppercase()

class Index {
    private val seen = HashMap<Slot, Token>()

    fun add(s: Slot, t: Token): Boolean {
        return seen.put(s, t) == null
    }

    fun first(): Token? = seen.get(Slot(0L))
}

fun main() {
    val slots = ArrayList<Slot>()
    slots.add(Slot(10L))
    slots.add(Slot(20L))
    println(bump(slots.get(1)))
    println(slots.get(0).n * 2)
    val maybe: Slot? = slots.get(0)
    println(maybe)
    println(slots.get(1))

    val tokens = ArrayList<Token>()
    tokens.add(Token("ab"))
    println(shout(tokens.get(0)))
    println(tokens.get(0).text.length)

    val counts = HashMap<String, Count>()
    counts.put("x", Count(1))
    val previous: Count? = counts.put("x", Count(2))
    println(previous)
    counts.put("x", Count(3))
    println(counts.get("x"))
    println(counts.get("missing") == null)

    val byName = HashMap<Count, String>()
    byName.put(Count(4), "four")
    println(byName.get(Count(4)))

    val index = Index()
    println(index.add(Slot(1L), Token("one")))
    println(index.add(Slot(1L), Token("uno")))
    println(index.first())

    val inferred = slots.get(1)
    println(inferred.n)
    val typed: Slot = slots.get(0)
    println(typed.n)
}
