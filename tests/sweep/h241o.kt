class Tree(val name: String) {
    private val children = mutableListOf<Node>()
    var depthLimit = 3

    inner class Node(val label: String, val depth: Int) {
        val owner: String
            get() = name

        fun describe(): String = "$owner/$label@$depth"

        fun child(label: String): Node {
            require(depth < depthLimit) { "too deep: $depth" }
            val n = Node(label, depth + 1)
            children.add(n)
            return n
        }
    }

    fun root(label: String): Node {
        val n = Node(label, 0)
        children.add(n)
        return n
    }

    fun count(): Int = children.size

    class Stats(val total: Int, val maxDepth: Int) {
        override fun toString(): String = "Stats(total=$total, maxDepth=$maxDepth)"
    }

    companion object {
        fun sample(): Tree {
            val t = Tree("docs")
            val r = t.root("intro")
            val s = r.child("basics")
            s.child("syntax")
            t.root("api")
            return t
        }

        fun stats(t: Tree): Stats = Stats(t.children.size, t.depthLimit)
    }

    fun walk(): List<String> = children.map { it.describe() }
}

class Outer {
    private var secret = 7

    class Nested {
        fun hello(): String = "nested hello"
    }

    inner class Inner {
        fun reveal(): Int = secret * 2

        fun bump() {
            secret++
        }
    }

    fun make(): Inner = Inner()
}

fun main() {
    val t = Tree.sample()
    println(t.count())
    for (line in t.walk()) println(line)
    println(Tree.stats(t))

    val n = t.root("extra")
    println(n.describe())
    try {
        n.child("a").child("b").child("c").child("d")
    } catch (e: IllegalArgumentException) {
        println(e.message)
    }
    println(t.walk().size)

    val o = Outer()
    val inner = o.make()
    println(inner.reveal())
    inner.bump()
    println(o.Inner().reveal())
    println(Outer.Nested().hello())
    val nestedInner = Outer().Inner()
    println(nestedInner.reveal())
    t.depthLimit = 10
    println(t.root("deep").child("x").describe())
}
