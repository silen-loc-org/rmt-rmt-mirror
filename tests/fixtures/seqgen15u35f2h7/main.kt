fun twoKinds(): Sequence<Int> = sequence {
    val s = "ab"
    var i = 1
    yield(i)
    i = i + 4
    yield(s.length)
    yield(i)
}

fun main() {
    println(twoKinds().toList())
}
