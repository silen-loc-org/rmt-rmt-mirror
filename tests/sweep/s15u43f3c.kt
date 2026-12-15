// Row 15u43f3c: a box's `valueOf` before a store, after a lambda's scope `nop` (kept outside a try range,
// dropped inside one, as kotlinc does), with `use` in a try range and a `map` into a temporary.
import java.io.ByteArrayInputStream

data class Emp(val name: String, val dept: String, val sal: Int)

fun total(es: List<Emp>): Map<String, Int> = es.groupBy { it.dept }.mapValues { (_, v) -> v.sumOf { it.sal } }

fun readSize(bytes: ByteArray): String = ByteArrayInputStream(bytes).use { it.readBytes().size.toString() }

fun main() {
    val es = listOf(Emp("a", "x", 3), Emp("b", "y", 5), Emp("c", "x", 4))
    println(total(es))
    println(es.sortedWith(compareBy<Emp> { it.dept }.thenByDescending { it.sal }).map { it.name })
    println(readSize(byteArrayOf(1, 2, 3)))
    val counts = es.map { it.sal }.map { it * 2 }
    println(counts)
}
