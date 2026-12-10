// An inner class reads the members of its outer class: a computed getter, a getter with a second read, a
// function, a computed `Int` getter, and a property initializer, each through the `this$0` of the instance.
class Tree(val label: String) {
    inner class Node(val name: String) {
        val owner: String get() = label
        val full: String get() = label + "/" + name
        val owner2: String = label
        val size: Int get() = label.length + name.length
        fun path(): String = "$label/$name"
    }
}

fun main() {
    val n = Tree("r").Node("x")
    println(n.owner)
    println(n.full)
    println(n.owner2)
    println(n.size)
    println(n.path())
}
