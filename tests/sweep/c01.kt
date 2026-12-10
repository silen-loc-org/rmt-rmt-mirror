// Inventory ledger: Java collections, value classes, Comparator lambdas and a sealed result type.
import java.util.ArrayDeque
import java.util.Collections
import java.util.TreeMap

@JvmInline
value class Sku(val code: String) {
    init {
        require(code.isNotBlank()) { "blank sku" }
    }

    fun prefix(): String = code.substringBefore('-')
}

@JvmInline
value class Qty(val units: Int) {
    operator fun plus(other: Qty): Qty = Qty(units + other.units)
    fun isEmpty(): Boolean = units == 0
}

sealed interface Move {
    val sku: Sku
}

data class Receive(override val sku: Sku, val qty: Qty) : Move
data class Ship(override val sku: Sku, val qty: Qty) : Move
data class Adjust(override val sku: Sku, val delta: Int) : Move

typealias Stock = TreeMap<String, Int>

class Ledger(private val history: ArrayDeque<String> = ArrayDeque()) {
    lateinit var owner: String
    private val stock: Stock = TreeMap()

    fun apply(move: Move): Result<Int> = runCatching {
        val key = move.sku.code
        val before = stock.getOrDefault(key, 0)
        val after = when (move) {
            is Receive -> before + move.qty.units
            is Ship -> {
                check(before >= move.qty.units) { "short by ${move.qty.units - before} of $key" }
                before - move.qty.units
            }
            is Adjust -> before + move.delta
        }
        stock[key] = after
        history.addLast("${move::class.simpleName}:$key:$after")
        after
    }

    fun snapshot(): List<Pair<String, Int>> = stock.entries.map { it.key to it.value }

    fun recent(n: Int): List<String> {
        val out = ArrayList<String>()
        val it = history.descendingIterator()
        while (it.hasNext() && out.size < n) out.add(it.next())
        return out
    }
}

fun main() {
    val ledger = Ledger()
    ledger.owner = "north"
    val moves = listOf(
        Receive(Sku("AB-1"), Qty(10)),
        Receive(Sku("AB-2"), Qty(4)),
        Ship(Sku("AB-1"), Qty(3)),
        Ship(Sku("AB-2"), Qty(9)),
        Adjust(Sku("CD-7"), 5),
        Adjust(Sku("AB-2"), -1),
    )
    var failures = 0
    for (m in moves) {
        val r = ledger.apply(m)
        r.onSuccess { println("ok ${m.sku.prefix()} -> $it") }
            .onFailure {
                failures++
                println("fail: ${it.message}")
            }
    }
    println("owner=${ledger.owner} failures=$failures")
    println("snapshot=${ledger.snapshot()}")
    println("recent=${ledger.recent(3)}")

    val byQty = ArrayList<Receive>()
    byQty.add(Receive(Sku("Z-9"), Qty(2)))
    byQty.add(Receive(Sku("A-1"), Qty(7)))
    byQty.add(Receive(Sku("M-4"), Qty(2)))
    byQty.sortWith(Comparator { a, b -> b.qty.units.compareTo(a.qty.units) })
    println(byQty.map { it.sku.code })
    Collections.reverse(byQty)
    println(byQty.map { it.qty.units })
    println("max=${Collections.max(byQty.map { it.qty.units })} min=${Collections.min(byQty.map { it.qty.units })}")

    val total = byQty.fold(Qty(0)) { acc, r -> acc + r.qty }
    println("total=${total.units} empty=${total.isEmpty()} zero=${Qty(0).isEmpty()}")
    println(Math.floorMod(-7, 3))
    println(Math.abs(-4) + Math.max(2, 9))
    val sb = StringBuilder()
    for (i in 1..4) sb.append(i).append(if (i < 4) "," else "")
    sb.insert(0, "[").append("]")
    println(sb.toString())
    println(sb.reverse())
    println(Sku("Q-5").prefix().repeat(3))
}
