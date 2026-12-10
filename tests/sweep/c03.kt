// Nested and inner classes: a file system tree with a path builder and an inner iterator.
class Tree(val label: String) {
    private val children = ArrayList<Node>()

    inner class Node(val name: String, val size: Int) {
        val owner: String get() = label

        fun path(): String = "$label/$name"

        fun weight(): Int = size + (if (name.endsWith("/")) 1 else 0)
    }

    class Builder(private val root: String) {
        private val entries = ArrayList<Pair<String, Int>>()

        fun file(name: String, size: Int): Builder {
            entries += name to size
            return this
        }

        fun dir(name: String): Builder = file("$name/", 0)

        fun build(): Tree {
            val tree = Tree(root)
            for ((n, s) in entries) tree.add(n, s)
            return tree
        }
    }

    fun add(name: String, size: Int) {
        children.add(Node(name, size))
    }

    fun nodes(): List<Node> = children

    operator fun get(index: Int): Node = children[index]

    fun totalWeight(): Int {
        var sum = 0
        for (n in children) sum += n.weight()
        return sum
    }

    companion object {
        fun of(vararg names: String): Tree {
            val t = Tree("auto")
            names.forEachIndexed { i, n -> t.add(n, i * 10) }
            return t
        }
    }
}

class Walker(private val tree: Tree) : Iterable<String> {
    override fun iterator(): Iterator<String> = object : Iterator<String> {
        private var pos = 0

        override fun hasNext(): Boolean = pos < tree.nodes().size

        override fun next(): String {
            val n = tree[pos++]
            return n.path()
        }
    }
}

fun main() {
    val tree = Tree.Builder("root")
        .file("a.txt", 12)
        .dir("src")
        .file("b.kt", 40)
        .file("c.md", 3)
        .build()

    for (node in tree.nodes()) {
        println("${node.name} size=${node.size} weight=${node.weight()} owner=${node.owner}")
    }
    println("total=${tree.totalWeight()}")

    val walker = Walker(tree)
    println(walker.toList())
    println(walker.joinToString(" | ") { it.substringAfterLast('/') })

    val auto = Tree.of("x", "yy", "zzz")
    println(auto.nodes().map { it.path() })
    println(auto[2].size)

    val inner = auto.nodes().first()
    println(inner.owner + " " + inner.path())

    val sizes = tree.nodes().associate { it.name to it.size }
    println(sizes)
    val biggest = sizes.maxByOrNull { it.value }
    println("biggest=${biggest?.key}")

    val names = tree.nodes().map { it.name }.sortedWith(compareBy({ it.length }, { it }))
    println(names)
    val pairs = names.zipWithNext()
    println(pairs)
    println(tree.nodes().sumOf { it.size } shr 1)
    println(tree.nodes().sumOf { it.size } xor 0x0F)
    println(Tree.Builder("empty").build().nodes().isEmpty())
    val deep = tree.nodes().flatMap { n -> List(2) { n.name.take(it + 1) } }
    println(deep.distinct())
}
