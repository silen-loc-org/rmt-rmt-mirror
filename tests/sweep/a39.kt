// Intersection bounds, runningFold and reduce, a generic pipeline of lambdas, and lambdas with receivers.
interface Named {
    val name: String
}

interface Priced {
    val price: Int
}

data class Product(override val name: String, override val price: Int, val stock: Int) : Named, Priced

data class Service(override val name: String, override val price: Int) : Named, Priced

fun <T> cheapest(items: List<T>): T? where T : Named, T : Priced =
    items.minByOrNull { it.price }

fun <T> labels(items: Iterable<T>): List<String> where T : Named = items.map { it.name.uppercase() }

fun <T, R> pipeline(start: T, vararg steps: (T) -> T, finish: (T) -> R): R {
    var cur = start
    for (s in steps) cur = s(cur)
    return finish(cur)
}

fun Int.applyTimes(f: Int.() -> Int, n: Int): Int {
    var acc = this
    repeat(n) { acc = acc.f() }
    return acc
}

class Report {
    private val lines = mutableListOf<String>()

    fun line(s: String) {
        lines.add(s)
    }

    fun section(title: String, body: Report.() -> Unit) {
        lines.add("== $title ==")
        body()
    }

    fun text(): String = lines.joinToString("\n")
}

fun report(build: Report.() -> Unit): String = Report().apply(build).text()

fun main() {
    val items: List<Product> = listOf(Product("pen", 3, 10), Product("desk", 120, 1), Product("cup", 5, 0))
    println(cheapest(items)?.name)
    println(labels(items))
    val svc = listOf(Service("repair", 40), Service("visit", 15))
    println(cheapest(svc)?.price)
    println(labels(svc))
    println(cheapest(emptyList<Product>()))
    val out = pipeline(3, { it + 4 }, { it * it }, finish = { "result=$it" })
    println(out)
    println(pipeline("ab", { it + it }, finish = String::length))
    println(2.applyTimes({ this * 3 }, 4))
    println(listOf(1, 2, 3, 4).runningFold(0) { acc, x -> acc + x })
    println(listOf(1, 2, 3, 4).runningReduce { acc, x -> acc * x })
    println(items.map { it.stock }.reduce { a, b -> a + b })
    println(items.sumOf { it.price * it.stock })
    val text = report {
        line("start")
        section("items") {
            items.forEach { line("${it.name}: ${it.stock}") }
        }
        line("end")
    }
    println(text)
}
