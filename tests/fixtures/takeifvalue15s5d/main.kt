fun mapNotNullTakeIf(l: List<String>): List<String> = l.mapNotNull { it.takeIf(String::isNotEmpty) }

fun mapTakeIf(l: List<String>): List<String?> = l.map { it.takeIf(String::isNotEmpty) }

fun mapTrimTakeIf(l: List<String>): List<String?> = l.map { it.trim().takeIf(String::isNotEmpty) }

fun mapTakeIfBlock(l: List<String>): List<String?> = l.map { it.takeIf { x -> x.isNotEmpty() } }

fun mapNotNullTakeIfBlock(l: List<String>): List<String> = l.mapNotNull { it.takeIf { x -> x.isNotEmpty() } }

fun main() {
    println(mapNotNullTakeIf(listOf("a", "")))
    println(mapTakeIf(listOf("a", "")))
    println(mapTrimTakeIf(listOf(" a", " ")))
    println(mapTakeIfBlock(listOf("a", "")))
    println(mapNotNullTakeIfBlock(listOf("a", "")))
}
