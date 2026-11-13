@Suppress("UNUSED_PARAMETER")
private fun hidden(n: Int): Int = n + 1

internal fun visible(n: Int): Int {
    return hidden(n)
}

private fun shout(s: String) {
    println(s)
}

private fun label(n: Int): String = "n"

fun main() {
    println(visible(1))
    shout("hi")
    println(label(2))
}
