@file:JvmMultifileClass
@file:JvmName("Util")

package p.q

@JvmSynthetic
fun hidden(): String = "h"

fun show(): String = hidden()

fun main() {
    println(show())
}
