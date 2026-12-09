fun longDown(n: Long) {
    for (i in n downTo 0L) print(i)
}

fun charVariable(c: Char) {
    for (x in c..'z') print(x)
}

fun main() {
    longDown(2L)
    charVariable('a')
}
