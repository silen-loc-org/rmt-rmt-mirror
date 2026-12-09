fun bump(a: IntArray, i: Int) {
    a[i]++
    a[i] += 2
    --a[i]
}

fun bumpBoxed(a: Array<Int>, i: Int) {
    a[i]++
    a[i] += 2
    --a[i]
}

fun postValue(a: IntArray, i: Int): Int = a[i]++

fun prefixValue(a: IntArray, i: Int): Int = ++a[i]

fun postBoxedValue(a: Array<Int>, i: Int): Int = a[i]--

fun prefixBoxedValue(a: Array<Int>, i: Int): Int = --a[i]

fun countLetters(text: String): IntArray {
    val counts = IntArray(26)
    for (c in text) counts[c - 'a']++
    return counts
}

fun shifted(a: IntArray, i: Int, j: Int) {
    a[i + j]++
    a[i + j]--
}

fun main() {
    val a = intArrayOf(1, 2, 3)
    bump(a, 1)
    println(a.toList())
    val b: Array<Int> = arrayOf(1, 2, 3)
    bumpBoxed(b, 2)
    println(b.toList())
    val v = a[0]++
    println(v)
    println(a[0])
    val w = ++b[1]
    println(w)
    println(postValue(a, 2))
    println(prefixValue(a, 2))
    println(postBoxedValue(b, 0))
    println(prefixBoxedValue(b, 0))
    println(countLetters("banana").filter { it > 0 }.toList())
    shifted(a, 0, 1)
    println(a.toList())
    println(b.toList())
}
