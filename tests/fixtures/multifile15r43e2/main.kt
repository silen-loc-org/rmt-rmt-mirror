@file:JvmMultifileClass
@file:JvmName("Util")

package p.q

private val secret: String = "s"

fun reveal(): String = secret

fun main() {
    println(reveal())
}
