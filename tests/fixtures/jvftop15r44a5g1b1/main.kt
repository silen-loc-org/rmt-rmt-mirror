@JvmField val top = 5
@JvmField var count = 1

fun main() {
    println(top)
    count = 6
    count++
    println(count)
    println(++count)
}
