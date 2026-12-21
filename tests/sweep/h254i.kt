fun sieve(n: Int): BooleanArray {
    val composite = BooleanArray(n + 1)
    for (i in 2..n) {
        if (composite[i]) continue
        var j = i * i
        while (j <= n) {
            composite[j] = true
            j += i
        }
    }
    return composite
}

fun main() {
    val a = IntArray(10) { it * it % 7 }
    println(a.joinToString())
    a.sortDescending()
    println(a.toList())
    val b = a.copyOf(14)
    b.fill(-1, 10, 14)
    println(b.contentToString())
    val c = b.copyOfRange(3, 8)
    println(c.contentToString() + " sum=" + c.sum())
    println(a.indices.filter { a[it] % 2 == 0 }.map { it * 3 })
    println(a.max() + a.min() * 2)

    val longs = LongArray(5) { 1L shl (it * 13) }
    longs[2] = longs[2] * 3 + Long.MAX_VALUE / 7
    longs[4] = longs[4] shl 20
    println(longs.toList())
    println(longs.sumOf { it % 1000 })
    longs.sort()
    println(longs[0] to longs.last())
    val lc = longs.copyOf().also { it.reverse() }
    println(lc.first() == longs.last())

    val chars = "hello world".toCharArray()
    chars.sort()
    println(String(chars))
    chars.reverse()
    val upper = CharArray(chars.size) { i ->
        if (chars[i].isLetter()) chars[i].uppercaseChar() else '_'
    }
    println(String(upper))
    for ((i, ch) in chars.withIndex()) {
        if (i % 4 == 0) print("$i$ch ")
    }
    println()
    val counts = IntArray(26)
    for (ch in chars) if (ch in 'a'..'z') counts[ch - 'a']++
    println(counts.withIndex().filter { it.value > 1 }.map { "${'a' + it.index}${it.value}" })

    val step = ('a'..'z' step 5).joinToString("")
    val rev = ('z' downTo 'v').toList()
    println("$step $rev")

    val comp = sieve(40)
    val primesFound = (2..40).filter { !comp[it] }
    println(primesFound)
    println(comp.count { it })

    val d = DoubleArray(4) { it / 2.0 }
    d[1] += 0.25
    println(d.joinToString(";"))
    println(d.average())

    val grid = Array(3) { r -> IntArray(4) { c -> r * 4 + c } }
    grid[1][2] = -grid[1][2]
    println(grid.joinToString("/") { it.joinToString(",") })
    val flat = grid.flatMap { it.toList() }.filter { it >= 0 }
    println(flat.size to flat.maxOrNull())

    val ints: IntArray = intArrayOf(5, 3, 9)
    val asList: List<Int> = ints.toList()
    ints[0] = 100
    println(asList + ints.toList())
    println(ints.sortedDescending() == listOf(100, 9, 3))
    println(ints.reversedArray().contentEquals(intArrayOf(9, 3, 100)))

    val bytes = byteArrayOf(1, -2, 127, -128)
    println(bytes.map { it.toInt() and 0xff })
    val shorts = ShortArray(3) { (it * 1000).toShort() }
    println(shorts.toList())
}
