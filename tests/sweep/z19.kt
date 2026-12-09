// const val of each primitive kind, top-level vars mutated from a lambda and from a function, `?.let` mutating a top-level var.
const val LIMIT: Int = 4
const val NAME = "rmt"
const val BIG: Long = 1L shl 40
const val RATIO: Double = 0.5
const val FLAG = true
const val LETTER = 'q'

var globalCount: Int = 0
var globalTotal: Long = 0L
var lastNote: String? = null

fun touch(n: Int) {
    globalCount += n
    globalTotal += n.toLong() * BIG
}

fun main() {
    val inc = { x: Int -> globalCount += x }
    for (i in 1..LIMIT) inc(i)
    println(globalCount)
    listOf(2L, 3L).forEach { globalTotal += it }
    println(globalTotal)
    touch(2)
    println(globalTotal)
    lastNote = "note $NAME"
    lastNote?.let { globalCount += it.length }
    println(globalCount)
    println("$NAME $BIG $RATIO $FLAG $LETTER")
    println(LIMIT * 2 + BIG.toInt())
    val pick = if (FLAG) LETTER else 'z'
    println(pick)
    println(RATIO * LIMIT)
    println(BIG / LIMIT)
}
