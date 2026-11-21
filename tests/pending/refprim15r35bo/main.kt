import java.util.concurrent.atomic.AtomicReference

class Box(val store: AtomicReference<String>) {
    fun put(values: List<String>) = values.forEach(store::set)
}

class Counter {
    fun size(values: List<String>): List<Int> = values.map(String::length)
    fun ok(value: String): List<Boolean> = listOf(value).map("x"::equals)
}

fun main() {
    val b = Box(AtomicReference("a"))
    b.put(listOf("q", "r"))
    println(b.store.get())
    println(Counter().size(listOf("abc", "de")))
    println(Counter().ok("x"))
}
