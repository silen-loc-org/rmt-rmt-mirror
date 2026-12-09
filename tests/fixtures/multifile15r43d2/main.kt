@file:JvmMultifileClass
@file:JvmName("Util")

package p.q

val label: String = "L"

var counter: Int = 0

private fun hidden(): String = "h"

fun show(): String = label + hidden()

fun main() {
    counter = counter + 1
    println(show())
    println(counter)
}
