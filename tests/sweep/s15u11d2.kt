fun countAll(list: List<String>): Int {
    var n = 0
    for ((_, _) in list.withIndex()) {
        n++
    }
    return n
}

fun blankArray(arr: Array<String>) {
    for ((_, _) in arr.withIndex()) {
        println("arr")
    }
    for ((i, _) in arr.withIndex()) {
        if (i == 1) continue
        println("arr index $i")
    }
}

fun blankInts(arr: IntArray): Int {
    var sum = 0
    for ((_, _) in arr.withIndex()) {
        sum += 1
    }
    for ((i, _) in arr.withIndex()) {
        sum += i
    }
    return sum
}

fun blankChars(s: CharSequence) {
    for ((_, _) in s.withIndex()) {
        print("c")
    }
    println()
    for ((i, _) in s.withIndex()) {
        if (i == 2) break
        println("chars $i")
    }
}

fun blankString(s: String) {
    for ((_, _) in s.withIndex()) {
        println("s")
    }
}

fun blankIterable(src: Iterable<String>) {
    for ((_, _) in src.withIndex()) {
        println("it")
    }
    for ((i, _) in src.withIndex()) {
        println("it $i")
    }
}

fun blankSet(set: Set<Int>) {
    for ((_, _) in set.withIndex()) {
        println("set")
    }
}

fun main() {
    println(countAll(listOf("a", "b", "c")))
    blankArray(arrayOf("x", "y"))
    println(blankInts(intArrayOf(4, 5, 6)))
    blankChars("abc")
    blankString("ab")
    blankIterable(listOf("p", "q"))
    blankSet(setOf(1, 2))
}
