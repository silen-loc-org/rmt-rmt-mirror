package p

fun f1(a: Array<String>) = a.fold(0) { acc, s -> acc + s.length }
