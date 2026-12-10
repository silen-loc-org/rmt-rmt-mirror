// Inner classes that read the members of their outer class from getters, an initializer and functions,
// in a plain class and in a generic one, and through a list of instances.
class Tree(val label: String) {
    private val nodes = ArrayList<Node>()

    inner class Node(val name: String, val size: Int) {
        val owner: String get() = label
        val path2: String get() = label + "/" + name
        val banner: String = "[" + label + "]"
        fun path(): String = "$label/$name"
        fun weight(): Int = size + label.length
    }

    fun add(name: String, size: Int): Node {
        val node = Node(name, size)
        nodes.add(node)
        return node
    }

    fun total(): Int = nodes.sumOf { it.weight() }
}

class Holder<T>(val item: T) {
    inner class Slot(val depth: Int) {
        val shown: String get() = item.toString() + "!"
        val tag: String = item.toString() + depth
        fun twice(): String = tag + tag
    }
}

fun main() {
    val tree = Tree("root")
    val a = tree.add("a", 3)
    val b = tree.add("bb", 5)
    println(a.owner)
    println(b.path2)
    println(a.banner + " " + b.banner)
    println(a.path())
    println(tree.total())
    val slot = Holder(7).Slot(2)
    println(slot.shown)
    println(slot.tag)
    println(slot.twice())
}
