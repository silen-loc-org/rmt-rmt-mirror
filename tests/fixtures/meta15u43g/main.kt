// Metadata of delegated interface properties with a getter body, nested classes with a companion,
// and anonymous objects that mention the type parameters of their function.
interface Measure {
    val raw: Int
    val display: String
        get() = "x$raw"
}

class Scaled(private val base: Measure) : Measure by base

interface Box<P, Q> {
    fun get(p: P): Q
}

fun <A, B> swap(): Box<B, A> = object : Box<B, A> {
    override fun get(p: B): A = TODO()
}

fun <A, B, C> skip(): Box<A, C> = object : Box<A, C> {
    override fun get(p: A): C = TODO()
}

class Tree(val label: String) {
    inner class Node(val name: String)

    class Builder {
        fun build(): Tree = Tree("b")
    }

    companion object {
        fun of(): Tree = Tree("c")
    }
}

fun main() {
    println(Scaled(object : Measure { override val raw: Int = 2 }).display)
    println(Tree.of().label)
}
