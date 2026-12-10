fun gen(): Iterator<Int> = iterator { yield(1); yield(2) }

fun main() {
    val it = gen()
    while (it.hasNext()) println(it.next())
}
