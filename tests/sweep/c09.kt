// Java collections in depth: ArrayDeque as a queue, Collections utilities, Arrays statics and a LinkedHashMap cache.
import java.util.ArrayDeque
import java.util.Arrays
import java.util.Collections
import java.util.LinkedHashMap

class LruCache<K, V>(private val capacity: Int) {
    private val map = object : LinkedHashMap<K, V>(16, 0.75f, true) {
        override fun removeEldestEntry(eldest: MutableMap.MutableEntry<K, V>?): Boolean =
            size > capacity
    }

    fun get(key: K, load: (K) -> V): V = map.getOrPut(key) { load(key) }

    fun keys(): List<K> = ArrayList(map.keys)

    val size: Int
        get() = map.size
}

fun bfs(adj: Map<Int, List<Int>>, start: Int): List<Int> {
    val order = ArrayList<Int>()
    val seen = HashSet<Int>()
    val queue = ArrayDeque<Int>()
    queue.offer(start)
    seen.add(start)
    while (!queue.isEmpty()) {
        val node = queue.poll()
        order.add(node)
        for (next in adj[node].orEmpty()) {
            if (seen.add(next)) queue.offer(next)
        }
    }
    return order
}

fun main() {
    val cache = LruCache<String, Int>(2)
    var loads = 0
    val loader: (String) -> Int = { k -> loads++; k.length * 10 }
    println(cache.get("a", loader))
    println(cache.get("bb", loader))
    println(cache.get("a", loader))
    println(cache.get("ccc", loader))
    println("keys=${cache.keys()} size=${cache.size} loads=$loads")

    val adj = mapOf(
        1 to listOf(2, 3),
        2 to listOf(4),
        3 to listOf(4, 5),
        4 to listOf(6),
        5 to listOf(6),
    )
    println(bfs(adj, 1))
    println(bfs(adj, 5))

    val nums = mutableListOf(5, 3, 9, 1, 7)
    Collections.sort(nums)
    println(nums)
    Collections.reverse(nums)
    println(nums)
    Collections.swap(nums, 0, nums.size - 1)
    println(nums)
    println(Collections.frequency(listOf(1, 2, 1, 1), 1))
    println(Collections.nCopies(3, "ab"))
    println(Collections.binarySearch(listOf(1, 4, 9, 16), 9))
    val unmod = Collections.unmodifiableList(nums)
    println(runCatching { (unmod as MutableList<Int>).add(0) }.isFailure)

    val arr = intArrayOf(4, 2, 8, 6)
    Arrays.sort(arr)
    println(Arrays.toString(arr))
    println(Arrays.binarySearch(arr, 6))
    val filled = IntArray(4)
    Arrays.fill(filled, 7)
    println(filled.toList())
    println(Arrays.equals(filled, intArrayOf(7, 7, 7, 7)))
    val copy = Arrays.copyOfRange(arr, 1, 3)
    println(copy.contentToString())
    val words = arrayOf("delta", "Alpha", "charlie")
    Arrays.sort(words, String.CASE_INSENSITIVE_ORDER)
    println(words.joinToString())
    println(Arrays.asList(1, 2, 3).sum())

    val deque = ArrayDeque<String>()
    deque.push("x")
    deque.addLast("y")
    deque.offerFirst("w")
    println(deque)
    println(deque.peekLast())
    println(deque.pop() + deque.pollLast())
    println(deque.size)
}
