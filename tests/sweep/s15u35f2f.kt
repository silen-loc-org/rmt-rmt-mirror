fun gen(): Iterator<Int> = iterator {
    yield(1)
    yield(2)
}

fun ranged(): Iterator<Int> = iterator { yieldAll(1..3); yield(9) }

fun main() {
    val it = gen()
    while (it.hasNext()) println(it.next())
    val other = ranged()
    while (other.hasNext()) println(other.next())
}
