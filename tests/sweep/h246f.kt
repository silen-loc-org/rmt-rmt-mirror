fun <T> List<T>.secondOrNull(): T? = if (size >= 2) this[1] else null

fun String?.orDash(): String = this?.takeIf { it.isNotBlank() } ?: "-"

fun <T : Any> T?.requireNotNullOr(fallback: () -> T): T = this ?: fallback()

fun <K, V : Comparable<V>> Map<K, V>.maxKey(): K? = entries.maxByOrNull { it.value }?.key

fun <T> MutableList<T>.swapFirstLast(): MutableList<T> {
    if (size > 1) {
        val t = this[0]
        this[0] = this[lastIndex]
        this[lastIndex] = t
    }
    return this
}

class Box<T>(var value: T)

fun <T> Box<T>.update(f: (T) -> T): Box<T> = apply { value = f(value) }

fun Int?.clampTo(lo: Int, hi: Int): Int = when {
    this == null -> lo
    this < lo -> lo
    this > hi -> hi
    else -> this
}

data class User(val name: String, val age: Int?, val email: String?)

fun User.summary(): String = with(this) {
    val a = age?.let { "$it years" } ?: "age?"
    "$name ($a) ${email.orDash()}"
}

fun main() {
    println(listOf(1, 2, 3).secondOrNull())
    println(emptyList<String>().secondOrNull())
    println(listOf("x").secondOrNull() ?: "none")
    println(null.orDash() + " " + "  ".orDash() + " " + "ok".orDash())
    println(null.requireNotNullOr { 7 } + 1)
    println("set".requireNotNullOr { "unused" })
    println(mapOf("a" to 3, "b" to 9, "c" to 5).maxKey())
    println(emptyMap<String, Int>().maxKey())
    println(mutableListOf(1, 2, 3, 4).swapFirstLast())
    println(mutableListOf("only").swapFirstLast())

    val box = Box(10).update { it * 3 }.update { it - 1 }
    println(box.value)

    println(5.clampTo(0, 3))
    println((-2).clampTo(0, 3))
    println((null as Int?).clampTo(1, 3))

    val users = listOf(
        User("ann", 31, "ann@x.io"),
        User("bob", null, null),
        User("cy", 7, " "),
    )
    users.forEach { println(it.summary()) }

    val result = listOf(3, 1, 4, 1, 5)
        .map { it * it }
        .filter { it > 2 }
        .also { println("kept ${it.size}") }
        .sortedDescending()
        .let { sorted -> sorted.take(2) }
        .run { joinToString("+") }
    println(result)

    val label = User("dee", 20, null).let {
        it.copy(age = (it.age ?: 0) + 1)
    }.run { "$name:$age" }
    println(label)

    val counter = mutableListOf<String>()
    val out = "chain".also { counter += "a:$it" }
        .let { it.uppercase() }
        .apply { counter += "b:$length" }
    println(out)
    println(counter)
    println(with(StringBuilder()) {
        append("x").append(1).append('y')
        toString()
    })
    val nullableLen: Int? = users.firstOrNull { it.name == "zed" }?.name?.length
    println(nullableLen?.let { it * 2 } ?: -1)
}
