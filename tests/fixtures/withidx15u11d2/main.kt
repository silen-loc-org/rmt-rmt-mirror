fun ls(list: List<String>) {
    for ((_, _) in list.withIndex()) {
        println("x")
    }
}

fun lsi(list: List<String>) {
    for ((i, _) in list.withIndex()) {
        println(i)
    }
}

fun lsv(list: List<String>) {
    for ((_, v) in list.withIndex()) {
        println(v)
    }
}

fun ast(arr: Array<String>) {
    for ((_, _) in arr.withIndex()) {
        println("x")
    }
}

fun asi(arr: Array<String>) {
    for ((i, _) in arr.withIndex()) {
        println(i)
    }
}

fun asv(arr: Array<String>) {
    for ((_, v) in arr.withIndex()) {
        println(v)
    }
}

fun ia(arr: IntArray) {
    for ((_, _) in arr.withIndex()) {
        println("x")
    }
}

fun iai(arr: IntArray) {
    for ((i, _) in arr.withIndex()) {
        println(i)
    }
}

fun iav(arr: IntArray) {
    for ((_, v) in arr.withIndex()) {
        println(v)
    }
}

fun cs(s: CharSequence) {
    for ((_, _) in s.withIndex()) {
        println("x")
    }
}

fun csi(s: CharSequence) {
    for ((i, _) in s.withIndex()) {
        println(i)
    }
}

fun csv(s: CharSequence) {
    for ((_, c) in s.withIndex()) {
        println(c)
    }
}

fun st(s: String) {
    for ((_, _) in s.withIndex()) {
        println("x")
    }
}

fun sti(s: String) {
    for ((i, _) in s.withIndex()) {
        println(i)
    }
}

fun stv(s: String) {
    for ((_, c) in s.withIndex()) {
        println(c)
    }
}

fun itr(src: Iterable<String>) {
    for ((_, _) in src.withIndex()) {
        println("x")
    }
}

fun itri(src: Iterable<String>) {
    for ((i, _) in src.withIndex()) {
        println(i)
    }
}

fun itrv(src: Iterable<String>) {
    for ((_, v) in src.withIndex()) {
        println(v)
    }
}

fun se(set: Set<String>) {
    for ((_, _) in set.withIndex()) {
        println("x")
    }
}

fun main() {
    ls(listOf("a", "b"))
    lsi(listOf("a", "b"))
    lsv(listOf("a", "b"))
    ast(arrayOf("a", "b"))
    asi(arrayOf("a", "b"))
    asv(arrayOf("a", "b"))
    ia(intArrayOf(1, 2))
    iai(intArrayOf(1, 2))
    iav(intArrayOf(1, 2))
    cs("ab")
    csi("ab")
    csv("ab")
    st("ab")
    sti("ab")
    stv("ab")
    itr(listOf("a", "b"))
    itri(listOf("a", "b"))
    itrv(listOf("a", "b"))
    se(setOf("a", "b"))
}
