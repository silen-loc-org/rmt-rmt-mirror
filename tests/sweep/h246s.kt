class LinkedStack<T> : Iterable<T> {
    private inner class Node(val value: T, val next: Node?)

    private var head: Node? = null

    var size: Int = 0
        private set

    fun push(x: T): LinkedStack<T> {
        head = Node(x, head)
        size++
        return this
    }

    fun pop(): T {
        val h = head ?: throw NoSuchElementException("empty stack")
        head = h.next
        size--
        return h.value
    }

    fun peekOrNull(): T? = head?.value

    override fun iterator(): Iterator<T> = object : Iterator<T> {
        private var cur: Node? = head

        override fun hasNext(): Boolean = cur != null

        override fun next(): T {
            val n = cur ?: throw NoSuchElementException()
            cur = n.next
            return n.value
        }
    }

    fun <R> mapStack(f: (T) -> R): LinkedStack<R> {
        val out = LinkedStack<R>()
        val items = toList().reversed()
        for (x in items) out.push(f(x))
        return out
    }

    override fun toString(): String = joinToString(prefix = "stack[", postfix = "]", limit = 5)
}

class Graph(private val n: Int) {
    private val adj = Array(n) { mutableListOf<Int>() }
    private var edgesAdded = 0

    fun edge(a: Int, b: Int) {
        adj[a].add(b)
        adj[b].add(a)
        edgesAdded++
    }

    fun bfs(start: Int): List<Int> {
        val dist = IntArray(n) { -1 }
        val queue = ArrayDeque<Int>()
        dist[start] = 0
        queue.add(start)
        val order = mutableListOf<Int>()
        while (queue.isNotEmpty()) {
            val v = queue.removeFirst()
            order += v
            for (w in adj[v].sorted()) {
                if (dist[w] == -1) {
                    dist[w] = dist[v] + 1
                    queue.addLast(w)
                }
            }
        }
        return order
    }

    fun components(): Int {
        val seen = BooleanArray(n)
        var count = 0
        for (s in 0 until n) {
            if (seen[s]) continue
            count++
            val stack = ArrayDeque(listOf(s))
            seen[s] = true
            while (stack.isNotEmpty()) {
                val v = stack.removeLast()
                for (w in adj[v]) {
                    if (!seen[w]) {
                        seen[w] = true
                        stack.addLast(w)
                    }
                }
            }
        }
        return count
    }

    val edgeCount: Int get() = edgesAdded
}

fun main() {
    val s = LinkedStack<Int>()
    s.push(1).push(2).push(3)
    println(s)
    println(s.size)
    println(s.toList())
    println(s.pop() + s.pop())
    println(s.peekOrNull())
    println(s.sum())
    val strs = s.mapStack { "#$it" }
    println(strs)
    println(strs.map { it.length }.sum())
    println(s.pop())
    println(runCatching { s.pop() }.exceptionOrNull()?.message)
    println(s.peekOrNull())
    println(s.size)

    val big = LinkedStack<String>()
    for (i in 1..7) big.push("s$i")
    println(big)
    println(big.count { it.endsWith("3") || it.endsWith("5") })
    val iter = big.iterator()
    var taken = 0
    while (iter.hasNext() && taken < 3) {
        print(iter.next() + " ")
        taken++
    }
    println()

    val g = Graph(7)
    g.edge(0, 1)
    g.edge(1, 2)
    g.edge(0, 3)
    g.edge(4, 5)
    println(g.bfs(0))
    println(g.bfs(5))
    println(g.components())
    println(g.edgeCount)
    g.edge(2, 3)
    println(g.components())
    println(g.bfs(6))
}
