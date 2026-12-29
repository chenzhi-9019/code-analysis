export function caption(record) {
    // Start the string.
    // Use an empty value.
    let label = "";
    // Read the name.
    const name = record.name;
    // Remove surrounding whitespace.
    // Use the trimmed name.
    label = name.trim();
    // Read the count.
    const n = record.count;
    // Check the count.
    // Show only positive values.
    if (n > 0) {
        // Open the bracket.
        label += " (";
        // Print the number.
        label += String(n);
        // Close the bracket.
        label += ")";
    }
    // Return the string.
    return label;
}
