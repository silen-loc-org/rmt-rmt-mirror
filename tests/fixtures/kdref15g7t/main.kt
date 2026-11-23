import kotlin.time.Duration

class BD<I, O>(val asOut: (I) -> O, val asIn: (O) -> I)

fun kd() = BD(Duration.Companion::parseIsoString, Duration::toIsoString)

fun main() {
    println(kd().asIn)
}
