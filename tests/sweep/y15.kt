// Inline functions with reified type parameters, noinline and crossinline parameters.
inline fun <reified T> List<Any>.filterType(): List<T> {
    val out = ArrayList<T>()
    for (x in this) if (x is T) out.add(x)
    return out
}

inline fun <reified T : Any> typeName(): String = T::class.simpleName ?: "anon"

inline fun repeatUntil(limit: Int, body: (Int) -> Boolean): Int {
    var i = 0
    while (i < limit) {
        if (body(i)) return i
        i++
    }
    return -1
}

inline fun withLog(tag: String, noinline describe: () -> String, action: () -> Unit) {
    println("begin $tag")
    action()
    println("end $tag: ${describe()}")
}

inline fun runAll(items: List<Int>, crossinline sink: (Int) -> Unit): Int {
    var n = 0
    items.forEach { sink(it); n++ }
    return n
}

fun main() {
    val mixed: List<Any> = listOf(1, "two", 3.0, "four", 5, 'c')
    println(mixed.filterType<String>())
    println(mixed.filterType<Int>().sum())
    println(mixed.filterType<Char>())
    println(typeName<Map<String, Int>>())
    println(typeName<StringBuilder>())
    val found = repeatUntil(10) { it * it > 20 }
    println(found)
    println(repeatUntil(3) { false })
    var counter = 0
    withLog("sum", { "count=$counter" }) {
        counter += 4
    }
    val collected = mutableListOf<String>()
    val n = runAll(listOf(7, 8, 9)) { collected.add("v$it") }
    println("$n $collected")
    val lambdaResult = repeatUntil(100) { i ->
        if (i == 5) return@repeatUntil 99 == 99
        false
    }
    println(lambdaResult)
}
