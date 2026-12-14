// A class with private `lazy` properties read in members, a lambda, an inner class and a nested class.
class Index(private val words: List<String>) {
    private val table: Map<String, Int> by lazy {
        println("building table")
        words.withIndex().associate { (i, w) -> w to i }
    }
    private val total: Int by lazy { words.size * 10 }
    private val title: String by lazy { "index(${words.size})" }

    fun at(word: String): Int? = table[word]
    fun scaled(): Int = total * 2
    fun thunk(): () -> String = { "$title/$total" }
    fun count(): Int {
        val f = { table.size }
        return f()
    }

    inner class Probe(val tag: String) {
        fun check(): String = "$tag:${total + 1}"
    }

    class Peek {
        fun read(ix: Index): Int = ix.total + ix.table.size
    }
}

fun main() {
    val ix = Index(listOf("a", "b", "c"))
    println(ix.at("b"))
    println(ix.at("zz"))
    println(ix.scaled())
    println(ix.thunk()())
    println(ix.count())
    println(ix.Probe("p").check())
    println(Index.Peek().read(ix))
}
