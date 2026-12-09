@file:JvmMultifileClass
@file:JvmName("Util")

package p.q

const val LIMIT: Int = 7

fun limit(): Int = LIMIT

fun main() {
    println(limit())
    println(LIMIT)
}
