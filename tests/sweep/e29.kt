// Word frequency and a prefix code: counts in a HashMap made deterministic by sorting, a priority of
// nodes kept in a list, a binary tree built bottom-up, and codes assigned by a recursive walk.
import java.util.TreeMap

sealed class Node(val weight: Int, val order: Int) {
    class Leaf(val symbol: Char, weight: Int, order: Int) : Node(weight, order)
    class Branch(val left: Node, val right: Node, order: Int) : Node(left.weight + right.weight, order)
}

fun frequencies(text: String): Map<Char, Int> {
    val counts = HashMap<Char, Int>()
    for (ch in text) if (ch != ' ') counts.merge(ch, 1) { a, b -> a + b }
    return counts
}

fun build(freq: Map<Char, Int>): Node {
    val nodes = mutableListOf<Node>()
    var order = 0
    for ((ch, n) in freq.toSortedMap()) nodes.add(Node.Leaf(ch, n, order++))
    while (nodes.size > 1) {
        nodes.sortWith(compareBy<Node>({ it.weight }, { it.order }))
        val a = nodes.removeAt(0)
        val b = nodes.removeAt(0)
        nodes.add(Node.Branch(a, b, order++))
    }
    return nodes.single()
}

fun codes(node: Node, prefix: String = "", out: TreeMap<Char, String> = TreeMap()): TreeMap<Char, String> {
    when (node) {
        is Node.Leaf -> out[node.symbol] = if (prefix.isEmpty()) "0" else prefix
        is Node.Branch -> {
            codes(node.left, prefix + "0", out)
            codes(node.right, prefix + "1", out)
        }
    }
    return out
}

fun encode(text: String, table: Map<Char, String>): String =
    text.filter { it != ' ' }.map { table.getValue(it) }.joinToString("")

fun decode(bits: String, root: Node): String {
    val sb = StringBuilder()
    var cur = root
    for (b in bits) {
        if (cur is Node.Branch) {
            cur = if (b == '0') (cur as Node.Branch).left else (cur as Node.Branch).right
        }
        if (cur is Node.Leaf) {
            sb.append((cur as Node.Leaf).symbol)
            cur = root
        }
    }
    return sb.toString()
}

fun main() {
    val text = "abracadabra alakazam"
    val freq = frequencies(text)
    println(freq.toSortedMap())
    val root = build(freq)
    println("total weight ${root.weight}")
    val table = codes(root)
    println(table)
    val bits = encode(text, table)
    println("bits=${bits.length} ${bits.take(24)}")
    println(decode(bits, root))
    println(decode(bits, root) == text.filter { it != ' ' })
    val single = build(mapOf('z' to 3))
    println(codes(single))
    val byWeight = freq.entries.sortedWith(compareByDescending<Map.Entry<Char, Int>> { it.value }.thenBy { it.key })
    println(byWeight.map { "${it.key}${it.value}" })
    println(freq.values.sum() == text.count { it != ' ' })
    println(table.keys.joinToString(""))
}
