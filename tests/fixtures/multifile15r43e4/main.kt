@file:JvmMultifileClass
@file:JvmName("Util")

package p.q

internal fun inner(): String = "i"

fun show(): String = inner()

fun main() {
    println(show())
}
